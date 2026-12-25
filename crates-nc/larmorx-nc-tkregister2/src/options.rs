// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! `tkregister2_cmdl`'s options (`tkregister2.cpp`: `parse_commandline`, `check_options`,
//! `dump_options`, `print_usage`, `print_help` and their helpers), read in the order given: an
//! option that names a registration file (`--fsl`, `--xfm`, `--ixfm`, `--lta`, `--vox2vox`, ...)
//! reads it at once.
//!
//! The options of the window the official build leaves out (`--plane`, `--slice`, `--volview`,
//! `--fov`, `--size`, `--2`, `--movscale`, `--movframe`, `--surf`, `--surf-rgb`, `--lh-only`,
//! `--rh-only`, `--inorm`, `--no-inorm`, `--fmov-targ`, `--tag`, `--notag`, `--contrast`,
//! `--midpoint`, `--title`, `--tcl`, `--fixonly`, `--mgz`) are read and checked, and change
//! nothing; so is `--float2int` (its code is checked and never used).

use std::io::Write;

use larmorx_core::defects::{FS_1770, FS_1778, FS_1780, FS_1781, FS_1784, FS_1787};
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_is_flag};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf, Stream};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc};
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_inverse};
use larmorx_freesurfer_core::sse::mul64;
use larmorx_freesurfer_core::utils::make_temp_file;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_gca::transform::{Xform, transform_read};
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, id_name_from_stem, string_to_type};
use larmorx_freesurfer_io::registerio::{float2int_code, regio_read_mincxfm};
use larmorx_freesurfer_mri::lta::LINEAR_RAS_TO_RAS;
use larmorx_freesurfer_volume::ltaops::lta_change_type;
use larmorx_freesurfer_volume::orient::check_orientation_string;
use larmorx_freesurfer_volume::rotmat::mri_angles2rot_mat;

use crate::register::{Run, SEGFAULT, fixed_buffer, print_matrix};

/// `print_usage()`'s text (`%s`: the program's name).
pub const USAGE: &str = include_str!("usage.txt");

/// `print_help()`'s text after the usage and the version.
pub const HELP: &str = include_str!("help.txt");

/// The atlas `--gca-skull` falls back on in FreeSurfer 8.2.0's source, which 8.2.0 no longer
/// installs, and the one 8.2.0's recon-all registers with the skull to (FS-1778).
const OLD_SKULL_GCA: &str = "RB_all_withskull_2008-03-26.gca";
const SKULL_GCA: &str = "RB_all_withskull_2020_01_02.gca";

/// The program's settings (its file-scope variables), with FreeSurfer's defaults.
pub struct Options {
    pub debug: bool,
    /// The target's name is relative to `SUBJECTS_DIR/<subject>/mri`.
    pub fstarg: bool,
    pub fixtkreg: bool,
    /// `mkheaderreg`: the registration comes from the volumes' headers (with [`Options::xfm`]).
    pub mkheaderreg: bool,
    pub mkheaderreg_center: bool,
    pub identityreg: bool,
    pub zero_cras: bool,
    pub fstal: bool,
    pub fixxfm: bool,
    pub fstaltarg: String,
    pub talxfmname: String,
    /// `fscale_2`: the movable's brightness, a register.dat's fourth line.
    pub fscale_2: f64,
    pub targ_vol_id: Option<String>,
    pub targ_vol_fmt: i32,
    pub mov_vol_id: Option<String>,
    pub mov_vol_fmt: i32,
    pub conform_target: bool,
    pub seg_vol_id: Option<String>,
    pub do_aseg: bool,
    pub do_aparc_aseg: bool,
    pub do_wmparc: bool,
    pub targ_ostr: Option<String>,
    pub mov_ostr: Option<String>,
    pub int_vol_id: Option<String>,
    pub int_regfname: Option<String>,
    /// An `--xfm` or `--ixfm` was given (`xfmfname`).
    pub xfmfname: bool,
    /// `XFM`: the native registration from the movable to the target.
    pub xfm: Option<Matrix>,
    pub regfname: Option<String>,
    pub ltafname: bool,
    /// `subjectid` (a C string).
    pub subjectid: Vec<u8>,
    pub subjectid_override: bool,
    pub angles: [f64; 3],
    pub mrot: Option<Matrix>,
    pub xyztrans: [f64; 3],
    pub mtrans: Option<Matrix>,
    pub det_file: Option<String>,
    pub fslregfname: Option<String>,
    pub fsl_reg_mat: Option<Matrix>,
    pub vox2vox: Option<Matrix>,
    pub ltaoutfname: Option<String>,
    pub inv_lta_out: bool,
    /// `--gca-skull` set [`Options::ltaoutfname`] to the subject's own file (FS-1777).
    pub lta_is_subjects: bool,
    pub fslregoutfname: Option<String>,
    pub freeviewfname: Option<String>,
    pub xfmoutfname: Option<String>,
    /// `subjectsdir` (`None`: not set, which only `--sd` allows, by default: FS-1770).
    pub subjectsdir: Option<String>,
    /// `FREESURFER_HOME` (`None`: not set, which only the default allows: FS-2023).
    pub freesurferhome: Option<String>,
}

impl Options {
    pub fn new(subjectsdir: Option<String>, freesurferhome: Option<String>) -> Options {
        Options {
            debug: false,
            fstarg: false,
            fixtkreg: true,
            mkheaderreg: false,
            mkheaderreg_center: false,
            identityreg: false,
            zero_cras: false,
            fstal: false,
            fixxfm: true,
            fstaltarg: "mni305.cor.mgz".to_owned(),
            talxfmname: "talairach.xfm".to_owned(),
            fscale_2: 0.0,
            targ_vol_id: None,
            targ_vol_fmt: MRI_VOLUME_TYPE_UNKNOWN,
            mov_vol_id: None,
            mov_vol_fmt: MRI_VOLUME_TYPE_UNKNOWN,
            conform_target: false,
            seg_vol_id: None,
            do_aseg: false,
            do_aparc_aseg: false,
            do_wmparc: false,
            targ_ostr: None,
            mov_ostr: None,
            int_vol_id: None,
            int_regfname: None,
            xfmfname: false,
            xfm: None,
            regfname: None,
            ltafname: false,
            subjectid: b"subject-unknown".to_vec(),
            subjectid_override: false,
            angles: [0.0; 3],
            mrot: None,
            xyztrans: [0.0; 3],
            mtrans: None,
            det_file: None,
            fslregfname: None,
            fsl_reg_mat: None,
            vox2vox: None,
            ltaoutfname: None,
            inv_lta_out: false,
            lta_is_subjects: false,
            fslregoutfname: None,
            freeviewfname: None,
            xfmoutfname: None,
            subjectsdir,
            freesurferhome,
        }
    }

    /// `subjectid` as a file name's part.
    pub fn subject(&self) -> String {
        String::from_utf8_lossy(&self.subjectid).into_owned()
    }

    /// `subjectsdir`; an option that needs it before `--sd` gave it ends the program with
    /// FreeSurfer's message.
    pub fn subjects_dir(&self, r: &mut Run) -> Result<String, Fatal> {
        match &self.subjectsdir {
            Some(d) => Ok(d.clone()),
            None => Err(no_subjects_dir(r)),
        }
    }

    /// A file of FreeSurfer's installation, needed here: its name, or by default an error that says so
    /// where `FREESURFER_HOME` is not set (FS-2023).
    pub fn installed(&self, r: &mut Run, file: &str) -> Result<String, Fatal> {
        match &self.freesurferhome {
            Some(home) => Ok(format!("{home}/{file}")),
            None => {
                let _ = writeln!(
                    r.out,
                    "ERROR: {file} of FreeSurfer's installation is needed, and FREESURFER_HOME is not set"
                );
                Err(Fatal::Exit(1))
            }
        }
    }
}

/// `ERROR: SUBJECTS_DIR undefined.`, status 1.
pub fn no_subjects_dir(r: &mut Run) -> Fatal {
    let _ = writeln!(r.out, "ERROR: SUBJECTS_DIR undefined. Use setenv or -sd");
    Fatal::Exit(1)
}

/// A C string for `%s`: `(null)` for a null pointer.
fn or_null(s: Option<&str>) -> &str {
    s.unwrap_or("(null)")
}

/// `print_usage()`.
fn print_usage(r: &mut Run) {
    let _ = r.out.write_all(USAGE.replacen("%s", r.name, 1).as_bytes());
}

/// `usage_exit()`: the usage, status 1.
pub fn usage_exit(r: &mut Run) -> Fatal {
    print_usage(r);
    Fatal::Exit(1)
}

/// `print_help()`: the usage, the version, the help, status 1.
fn print_help(r: &mut Run) -> Fatal {
    print_usage(r);
    let _ = writeln!(r.out, "\n{}", get_version());
    let _ = r.out.write_all(HELP.as_bytes());
    Fatal::Exit(1)
}

/// `argnerr(option, n)`: `ERROR: <option> flag needs <n> argument(s)` on standard error, status 255.
fn argnerr(r: &mut Run, option: &str, n: i32) -> Fatal {
    cmd_arg_n_err(r.err, option, n)
}

/// `singledash(flag)`.
fn singledash(flag: &str) -> bool {
    let b = flag.as_bytes();
    b.len() >= 2 && b[0] == b'-' && b[1] != b'-'
}

/// `isflag(flag)`: `--` and at least two characters.
fn isflag(flag: &str) -> bool {
    cmd_is_flag(flag)
}

/// `nth_is_arg(nargc, argv, nth)`: the `nth` (0-based) argument exists and is not a flag.
fn nth_is_arg(rest: &[String], nth: usize) -> bool {
    rest.get(nth).is_some_and(|a| !isflag(a))
}

/// `sscanf(s, "%lf", &v)`: `v` stays as it was when no number is read.
fn scan_lf_into(g: &mut Globals, s: &str, v: &mut f64) {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let x = sc.lf(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1
        && let Some(x) = x
    {
        *v = x;
    }
}

/// `sscanf(s, "%d", &v)`, as [`scan_lf_into`].
fn scan_d_into(g: &mut Globals, s: &str, v: &mut i32) {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let x = sc.d(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1
        && let Some(x) = x
    {
        *v = x;
    }
}

/// `checkfmt(fmt)`: the volume format's code, or `ERROR: format string <f> unrecognized`, status 1.
fn checkfmt(g: &mut Globals, r: &mut Run, fmt: &str) -> Result<i32, Fatal> {
    let id = string_to_type(g, fmt);
    if id == MRI_VOLUME_TYPE_UNKNOWN {
        let _ = writeln!(r.out, "ERROR: format string {fmt} unrecognized");
        return Err(Fatal::Exit(1));
    }
    Ok(id)
}

/// `--mov-orientation`, `--targ-orientation`: the string checked at once.
fn orientation(g: &mut Globals, r: &mut Run, what: &str, ostr: &str) -> Result<String, Fatal> {
    if let Some(e) = check_orientation_string(g, ostr.as_bytes()) {
        let _ = writeln!(r.out, "ERROR: with {what} orientation string {ostr}");
        let _ = r.out.write_all(&e);
        let _ = writeln!(r.out);
        return Err(Fatal::Exit(1));
    }
    Ok(ostr.to_owned())
}

/// `read_fslreg(fname)`: sixteen `%f` numbers row by row, printed.
fn read_fslreg(g: &mut Globals, r: &mut Run, fname: &str) -> Result<Matrix, Fatal> {
    let mut fp = match CFile::open(r.dir, fname, "r") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            let _ = writeln!(r.out, "ERROR: cannot open {fname}");
            return Err(Fatal::Exit(1));
        }
    };
    let mut m = matrix_alloc(g, r.out, r.err, 4, 4, MATRIX_REAL)?.expect("a 4 x 4 matrix");
    for i in 0..4 {
        for j in 0..4 {
            let mut errno = g.errno;
            let (n, v) = {
                let mut s = Scanf::new(&mut fp);
                let v = s.f(&mut errno, true);
                (s.finish(&mut errno), v)
            };
            g.errno = errno;
            match v.filter(|_| n == 1) {
                Some(v) => m.set_relt(i + 1, j + 1, v),
                None => {
                    let _ = writeln!(r.out, "ERROR: reading {fname}, row {i}, col {j}");
                    return Err(Fatal::Exit(1));
                }
            }
        }
    }
    let _ = writeln!(r.out, "---- FSL registration matrix --------");
    print_matrix(g, r, Some(&m));
    let _ = writeln!(r.out, "---------------------------------------");
    Ok(m)
}

/// `Load4x4(fname)`: a 4 x 4 matrix in text; lines starting with `#` (its first 999 characters
/// after the sign) and line ends are passed over; `None` after its message.
fn load4x4(g: &mut Globals, r: &mut Run, fname: &str) -> Result<Option<Matrix>, Fatal> {
    let mut fp = match CFile::open(r.dir, fname, "r") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            let _ = writeln!(r.out, "ERROR: cannot open {fname} for reading");
            return Ok(None);
        }
    };
    let mut m = matrix_alloc(g, r.out, r.err, 4, 4, MATRIX_REAL)?.expect("a 4 x 4 matrix");
    let (mut row, mut col) = (1, 1);
    while row < 5 {
        match fp.peek() {
            None => {
                let _ = writeln!(r.out, "ERROR: reading {fname}: EOF at r={row} c={col} ");
                return Ok(None);
            }
            Some(b'#') => {
                fp.bump();
                fp.fgets(1000);
                continue;
            }
            Some(b'\n' | b'\r') => {
                fp.bump();
                continue;
            }
            Some(_) => {}
        }
        let mut errno = g.errno;
        let (n, v) = {
            let mut s = Scanf::new(&mut fp);
            let v = s.f(&mut errno, true);
            (s.finish(&mut errno), v)
        };
        g.errno = errno;
        let Some(v) = v.filter(|_| n == 1) else {
            let _ = writeln!(r.out, "ERROR: reading {fname}: item r={row} c={col} ");
            return Ok(None);
        };
        m.set_relt(row, col, v);
        col += 1;
        if col == 5 {
            col = 1;
            row += 1;
        }
    }
    Ok(Some(m))
}

/// `MatrixInverse(m, NULL)` of a registration an option read: a matrix without an inverse gives a
/// null pointer, which FreeSurfer then takes for "no matrix": the registration of the headers alone,
/// without a word (FS-1780, `reproduce`); by default an error, status 1.
fn inverse_of(
    g: &mut Globals,
    r: &mut Run,
    m: &Matrix,
    what: &str,
) -> Result<Option<Matrix>, Fatal> {
    let inv = matrix_inverse(g, r.out, r.err, Some(m), None)?.into_new();
    if inv.is_none() {
        g.notices.add(
            &FS_1780,
            format!("the matrix of {what} has no inverse: FreeSurfer goes on without it (the registration of the headers alone)"),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(r.err, "ERROR: the matrix of {what} has no inverse");
            return Err(Fatal::Exit(1));
        }
    }
    Ok(inv)
}

/// The linear transform `TransformRead(fname)` gives, as a RAS to RAS one: its first matrix, its
/// subject and its destination volume's name (`--lta`, `--lta-inv`, `--gca`, `--gca-skull`).
struct RasLta {
    m: Matrix,
    subject: Vec<u8>,
    dst_fname: String,
}

fn read_ras_lta(g: &mut Globals, r: &mut Run, fname: &str) -> Result<RasLta, Fatal> {
    let env = r.env.clone();
    let Some(t) = transform_read(g, r.out, r.err, &env, r.dir, fname)? else {
        return Err(Fatal::Exit(1));
    };
    let mut lta = match t.xform {
        Xform::Lta(l) => l,
        Xform::Morph(_) => {
            // FreeSurfer reads the morph's memory as a linear transform array
            g.notices.add(
                &FS_1787,
                format!(
                    "{fname} is a morph: FreeSurfer reads its memory as a linear transform array"
                ),
            );
            let _ = r.out.flush();
            let _ = writeln!(
                r.err,
                "ERROR: {fname} is a nonlinear morph, not a linear transform"
            );
            return Err(Fatal::Exit(1));
        }
    };
    if lta.ltype != LINEAR_RAS_TO_RAS {
        let _ = writeln!(r.out, "INFO: LTA input is not RAS to RAS...converting...");
        lta_change_type(g, r.out, r.err, &env, &mut lta, LINEAR_RAS_TO_RAS)?;
    }
    if lta.ltype != LINEAR_RAS_TO_RAS {
        let _ = writeln!(r.out, "ERROR: LTA input is not RAS to RAS");
        return Err(Fatal::Exit(1));
    }
    let subject = lta.subject.c_bytes().to_vec();
    let first = lta.xforms.into_iter().next();
    let Some((m, dst_fname)) =
        first.and_then(|x| x.m_l.map(|m| (m, x.dst.fname.to_string_lossy())))
    else {
        // an array without a transform or a matrix (a file that says 0 transforms): memory past it
        g.notices.add(
            &FS_1787,
            format!("{fname} holds no transform: FreeSurfer reads past the array"),
        );
        let _ = r.out.flush();
        let _ = writeln!(r.err, "ERROR: {fname} holds no transform");
        return Err(Fatal::Exit(1));
    };
    Ok(RasLta {
        m,
        subject,
        dst_fname,
    })
}

/// `makeTempFile(suffix)`, the registration file of `--check-reg`, `--feat` and `--gca-skull`.
fn temp_file(g: &mut Globals, r: &mut Run, suffix: &str) -> Result<String, Fatal> {
    let env = r.env.clone();
    make_temp_file(g, &env, r.dir, r.err, suffix)
}

/// FSL's template `avg152T1<which>`: `$FSLDIR/etc/standard`'s, else `$FSLDIR/data/standard`'s.
fn fsl_template(g: &mut Globals, r: &mut Run, which: &str) -> Result<Option<String>, Fatal> {
    let fsldir = r
        .env
        .get("FSLDIR")
        .map(|v| v.to_string_lossy().into_owned());
    let d = or_null(fsldir.as_deref()).to_owned();
    let mut found = None;
    for sub in ["etc", "data"] {
        let stem = format!("{d}/{sub}/standard/avg152T1{which}");
        fixed_buffer(g, r, stem.len(), 2000, "FSL's template")?;
        let _ = writeln!(r.out, "Trying {stem}");
        found = id_name_from_stem(g, r.dir, &stem);
        if found.is_some() {
            break;
        }
    }
    Ok(found)
}

/// FS-1784: FSL's template is nowhere under `FSLDIR` (or that is not set). `--fsl-targ` and
/// `--fsl-targ-lr` end with status 1 without a word; `--feat` goes on as if no target were given (the
/// `orig` volume of `subject-unknown`). By default a clear error, status 1.
fn no_template(g: &mut Globals, r: &mut Run, option: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1784,
        format!("{option}: FSL's template avg152T1 is not under FSLDIR"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = r.out.flush();
    let _ = writeln!(
        r.err,
        "ERROR: {option} needs FSL's template avg152T1: none found under FSLDIR ({})",
        r.env
            .get("FSLDIR")
            .map_or("not set".into(), |v| v.to_string_lossy())
    );
    Err(Fatal::Exit(1))
}

/// `parse_commandline(argc, argv)` on the arguments after the program's name.
pub fn parse_commandline(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    args: &[String],
) -> Result<(), Fatal> {
    let mut at = 0;
    while at < args.len() {
        if o.debug {
            let _ = writeln!(r.out, "{} {}", args.len() - at, args[at]);
        }
        let option = args[at].as_str();
        let rest = &args[at + 1..];
        at += 1 + one_option(g, r, o, option, rest)?;
    }
    Ok(())
}

/// One option: the number of arguments it takes. The first group's names count in any case
/// (`strcasecmp`), the others' as written.
fn one_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    option: &str,
    rest: &[String],
) -> Result<usize, Fatal> {
    macro_rules! need {
        ($n:expr) => {
            if rest.len() < $n {
                return Err(argnerr(r, option, $n));
            }
        };
    }
    // the options with --fstal's settings
    let fstal = |o: &mut Options| {
        o.fstal = true;
        o.fscale_2 = 1.0;
        o.zero_cras = true;
    };
    match option.to_ascii_lowercase().as_str() {
        "--help" => return Err(print_help(r)),
        "--version" => {
            let _ = writeln!(r.out, "{}", get_version());
            return Err(Fatal::Exit(1));
        }
        "--debug" => o.debug = true,
        "--fstarg" => o.fstarg = true,
        "--nofstarg" => o.fstarg = false,
        "--nofix" => o.fixtkreg = false,
        "--fixonly" | "--inorm" | "--no-inorm" | "--noedit" | "--fmov-targ" | "--tag"
        | "--notag" | "--mgz" | "--lh-only" | "--rh-only" | "--2" => {}
        "--regheader" => o.mkheaderreg = true,
        "--regheader-center" => {
            o.mkheaderreg = true;
            o.mkheaderreg_center = true;
        }
        "--identity" => o.identityreg = true,
        "--zero-cras" => o.zero_cras = true,
        "--no-zero-cras" => o.zero_cras = false,
        "--fstal" => fstal(o),
        "--fstal-targ" => {
            need!(1);
            o.fstaltarg = rest[0].clone();
            fstal(o);
            return Ok(1);
        }
        "--fstal-avi" => {
            o.fstaltarg = "711-2C_as_mni_average_305.4dfp.img".to_owned();
            fstal(o);
        }
        "--fixxfm" => o.fixxfm = true,
        "--nofixxfm" => o.fixxfm = false,
        "--check-reg" | "--check" | "--junk" => {
            o.regfname = Some(temp_file(g, r, ".dat")?);
        }
        "--size" => {
            // the window's size, which nothing uses here; FreeSurfer reads the value of an option
            // that has none (FS-1781)
            if rest.is_empty() {
                g.notices.add(
                    &FS_1781,
                    "--size without its value: FreeSurfer reads past its arguments and crashes",
                );
                return Err(if g.notices.reproduce() {
                    Fatal::Exit(SEGFAULT)
                } else {
                    argnerr(r, option, 1)
                });
            }
            return Ok(1);
        }
        "--conf-targ" => o.conform_target = true,
        "--rot" => {
            need!(3);
            for (word, a) in rest.iter().zip(o.angles.iter_mut()) {
                scan_lf_into(g, word, a);
            }
            for a in &mut o.angles {
                *a = mul64(*a, std::f64::consts::PI / 180.0);
            }
            o.mrot = Some(mri_angles2rot_mat(g, r.out, r.err, &o.angles)?);
            return Ok(3);
        }
        "--trans" => {
            need!(3);
            for (word, v) in rest.iter().zip(o.xyztrans.iter_mut()) {
                scan_lf_into(g, word, v);
            }
            let mut m = matrix_identity(g, r.out, r.err, 4, None)?.unwrap_new();
            for (i, v) in o.xyztrans.iter().enumerate() {
                m.set_relt(i as i32 + 1, 4, *v as f32);
            }
            o.mtrans = Some(m);
            return Ok(3);
        }
        _ => return one_exact_option(g, r, o, option, rest),
    }
    Ok(0)
}

/// The options whose names count as written (`strcmp`).
fn one_exact_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    option: &str,
    rest: &[String],
) -> Result<usize, Fatal> {
    macro_rules! need {
        ($n:expr) => {
            if rest.len() < $n {
                return Err(argnerr(r, option, $n));
            }
        };
    }
    match option {
        "--fsl-targ" | "--fsl-targ-lr" => {
            let which = if option == "--fsl-targ" {
                ""
            } else {
                "_LR-marked"
            };
            o.targ_vol_id = fsl_template(g, r, which)?;
            if o.targ_vol_id.is_none() {
                no_template(g, r, option)?;
                return Err(Fatal::Exit(1));
            }
            return Ok(0);
        }
        "--aseg" => o.do_aseg = true,
        "--aparc+aseg" => o.do_aparc_aseg = true,
        "--wmparc" => o.do_wmparc = true,
        "--ltaout-inv" => o.inv_lta_out = true,
        "--surf" | "--surfs" => {
            if nth_is_arg(rest, 0) {
                let _ = writeln!(r.out, "surfname set to {}", rest[0]);
                return Ok(1);
            }
        }
        "--int" => {
            need!(2);
            o.int_vol_id = Some(rest[0].clone());
            o.int_regfname = Some(rest[1].clone());
            return Ok(2);
        }
        "--surf-rgb" => {
            need!(3);
            return Ok(3);
        }
        "--targ" | "--mov" => {
            need!(1);
            let fmt = if nth_is_arg(rest, 1) {
                Some(checkfmt(g, r, &rest[1])?)
            } else {
                None
            };
            let (id, f) = if option == "--targ" {
                (&mut o.targ_vol_id, &mut o.targ_vol_fmt)
            } else {
                (&mut o.mov_vol_id, &mut o.mov_vol_fmt)
            };
            *id = Some(rest[0].clone());
            if let Some(fmt) = fmt {
                *f = fmt;
                return Ok(2);
            }
            return Ok(1);
        }
        "--seg" | "--targ-orientation" | "--mov-orientation" | "--movbright" | "--fmov"
        | "--movscale" | "--movframe" | "--slice" | "--plane" | "--volview" | "--talxfmname"
        | "--xfm" | "--ixfm" | "--reg" | "--lta" | "--lta-inv" | "--det" | "--fsfeat"
        | "--feat" | "--fslreg" | "--fsl" | "--gca-skull" | "--gca" | "--vox2vox" | "--ltaout"
        | "--fslregout" | "--freeview" | "--xfmout" | "--float2int" | "--subject" | "--s"
        | "--sd" | "--title" | "--tcl" | "--gdiagno" | "--contrast" | "--midpoint" | "--fov" => {
            need!(1);
            one_value(g, r, o, option, &rest[0])?;
            return Ok(1);
        }
        _ => {
            let _ = writeln!(r.err, "ERROR: Option {option} unknown");
            if singledash(option) {
                let _ = writeln!(r.err, "       Did you really mean -{option} ?");
            }
            return Err(Fatal::Exit(-1));
        }
    }
    Ok(0)
}

/// `subjectid` set whole, into its 1,000 bytes (FS-1782; `room`: 1,001 where it is copied without its
/// end, `memmove`).
fn set_subject(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    s: &[u8],
    room: usize,
) -> Result<(), Fatal> {
    fixed_buffer(g, r, s.len(), room, "the subject's name")?;
    o.subjectid = s.to_vec();
    Ok(())
}

/// An option of one value.
fn one_value(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    option: &str,
    v: &str,
) -> Result<(), Fatal> {
    let given = || Some(v.to_owned());
    match option {
        "--seg" => o.seg_vol_id = given(),
        "--targ-orientation" => o.targ_ostr = Some(orientation(g, r, "target", v)?),
        "--mov-orientation" => o.mov_ostr = Some(orientation(g, r, "mov", v)?),
        "--movbright" | "--fmov" => scan_lf_into(g, v, &mut o.fscale_2),
        "--plane" => {
            if !["cor", "sag", "ax", "hor"].contains(&v) {
                let _ = writeln!(r.out, "ERROR: orientation {v} unrecognized");
                return Err(Fatal::Exit(1));
            }
        }
        "--volview" => {
            if !["mov", "targ"].contains(&v) {
                let _ = writeln!(r.out, "ERROR: volview {v} unrecognized");
                return Err(Fatal::Exit(1));
            }
        }
        "--talxfmname" => {
            o.talxfmname = v.to_owned();
            o.fstal = true;
            o.fscale_2 = 1.0;
        }
        "--xfm" | "--ixfm" => {
            o.xfmfname = true;
            let _ = writeln!(r.out, "INFO: reading xfm file {v}, trying as MINC xfm ");
            let x = regio_read_mincxfm(g, r.out, r.err, r.dir, v, false)?;
            if x.status != 0 {
                return Err(Fatal::Exit(1));
            }
            o.xfm = x.r;
            if option == "--ixfm" {
                let _ = writeln!(r.out, "inverting registration");
                let m = o.xfm.take().expect("the matrix read");
                o.xfm = inverse_of(g, r, &m, v)?;
            }
            o.mkheaderreg = true;
        }
        "--reg" => o.regfname = given(),
        "--lta" | "--lta-inv" => {
            o.ltafname = true;
            let l = read_ras_lta(g, r, v)?;
            // the volumes' geometries in the file are not used: the headers' are
            let _ = r.out.write_all(b"lta->subject ");
            let _ = r.out.write_all(&l.subject);
            let _ = writeln!(r.out);
            if !l.subject.is_empty() {
                set_subject(g, r, o, &l.subject, 1001)?;
            }
            o.xfm = if option == "--lta-inv" {
                let _ = writeln!(r.out, "Inverting LTA");
                inverse_of(g, r, &l.m, v)?
            } else {
                Some(l.m)
            };
            o.mkheaderreg = true;
        }
        "--det" => o.det_file = given(),
        "--fsfeat" => {
            let reg = format!("{v}/reg/freesurfer/register.dat");
            fixed_buffer(g, r, reg.len(), 2000, "the registration's name")?;
            if fio_file_exists_readable(g, r.dir, &reg) == 0 {
                let _ = writeln!(r.out, "ERROR: cannot find {reg}");
                return Err(Fatal::Exit(1));
            }
            o.regfname = Some(reg);
            o.mov_vol_id = id_name_from_stem(g, r.dir, &format!("{v}/example_func"));
        }
        "--feat" => {
            // the template's stem itself is looked for under etc/ (no such file in FSL's
            // directory): the one under data/ is taken
            let d = r
                .env
                .get("FSLDIR")
                .map(|v| v.to_string_lossy().into_owned());
            let d = or_null(d.as_deref()).to_owned();
            let mut stem = format!("{d}/etc/standard/avg152T1");
            fixed_buffer(g, r, stem.len(), 2000, "FSL's template")?;
            if fio_file_exists_readable(g, r.dir, &stem) == 0 {
                stem = format!("{d}/data/standard/avg152T1");
                fixed_buffer(g, r, stem.len(), 2000, "FSL's template")?;
            }
            o.targ_vol_id = id_name_from_stem(g, r.dir, &stem);
            if o.targ_vol_id.is_none() {
                no_template(g, r, option)?;
            }
            o.mov_vol_id = id_name_from_stem(g, r.dir, &format!("{v}/example_func"));
            let reg = format!("{v}/reg/example_func2standard.mat");
            fixed_buffer(g, r, reg.len(), 2000, "the registration's name")?;
            o.fsl_reg_mat = Some(read_fslreg(g, r, &reg)?);
            o.fslregfname = Some(reg.clone());
            o.fslregoutfname = Some(reg);
            o.regfname = Some(temp_file(g, r, "")?);
        }
        "--fslreg" | "--fsl" => {
            o.fslregfname = given();
            o.fsl_reg_mat = Some(read_fslreg(g, r, v)?);
        }
        "--gca-skull" | "--gca" => gca(g, r, o, option == "--gca-skull", v)?,
        "--vox2vox" => {
            let Some(m) = load4x4(g, r, v)? else {
                return Err(Fatal::Exit(1));
            };
            let _ = writeln!(r.out, "Vox2Vox Matrix ");
            print_matrix(g, r, Some(&m));
            o.vox2vox = Some(m);
            o.mkheaderreg = true;
        }
        "--ltaout" => {
            o.ltaoutfname = given();
            o.lta_is_subjects = false;
        }
        "--fslregout" => o.fslregoutfname = given(),
        "--freeview" => o.freeviewfname = given(),
        "--xfmout" => o.xfmoutfname = given(),
        "--float2int" => {
            if float2int_code(v.as_bytes()) == -1 {
                let _ = writeln!(r.out, "ERROR: float2int method {v} unrecognized");
                return Err(Fatal::Exit(1));
            }
        }
        "--subject" | "--s" => {
            set_subject(g, r, o, v.as_bytes(), 1001)?;
            o.subjectid_override = true;
        }
        "--sd" => {
            // FS-1770: FreeSurfer has read the variable already and never looks at it again
            r.env.set("SUBJECTS_DIR", v);
            if o.subjectsdir.as_deref() != Some(v) {
                g.notices.add(
                    &FS_1770,
                    format!("--sd {v}: FreeSurfer keeps the SUBJECTS_DIR of its environment"),
                );
                if g.notices.fix() {
                    o.subjectsdir = given();
                }
            }
        }
        "--gdiagno" => {
            let mut level = g.gdiag_no;
            scan_d_into(g, v, &mut level);
            g.gdiag_no = level;
        }
        // the window's options
        _ => {}
    }
    Ok(())
}

/// `--gca <subject>`, `--gca-skull <subject>`: the subject's registration to the atlas
/// (`mri/transforms/talairach.lta`, `talairach_with_skull.lta`), its target `mri/T1.mgz` or
/// `mri/nu.mgz` and its atlas.
fn gca(g: &mut Globals, r: &mut Run, o: &mut Options, skull: bool, v: &str) -> Result<(), Fatal> {
    set_subject(g, r, o, v.as_bytes(), 1000)?;
    let mri = format!("{}/{v}/mri", o.subjects_dir(r)?);
    let lta = format!(
        "{mri}/transforms/{}",
        if skull {
            "talairach_with_skull.lta"
        } else {
            "talairach.lta"
        }
    );
    fixed_buffer(g, r, lta.len(), 2000, "the transform's name")?;
    let l = read_ras_lta(g, r, &lta)?;
    if skull {
        o.ltaoutfname = Some(lta.clone());
        o.lta_is_subjects = true;
    }
    o.xfm = inverse_of(g, r, &l.m, &lta)?;
    o.targ_vol_id = Some(format!("{mri}/{}", if skull { "nu.mgz" } else { "T1.mgz" }));
    let mut mov = l.dst_fname;
    if skull {
        if fio_file_exists_readable(g, r.dir, &mov) == 0 {
            let average = o.installed(r, "average")?;
            mov = format!("{average}/{OLD_SKULL_GCA}");
            if fio_file_exists_readable(g, r.dir, &mov) == 0 {
                g.notices.add(
                    &FS_1778,
                    format!("the atlas {OLD_SKULL_GCA}, which FreeSurfer falls back on, is not in FreeSurfer 8.2.0"),
                );
                if g.notices.fix() {
                    mov = format!("{average}/{SKULL_GCA}");
                }
            }
            fixed_buffer(g, r, mov.len(), 2000, "the atlas's name")?;
        }
        if o.regfname.is_none() {
            o.regfname = Some(temp_file(g, r, "")?);
        }
    }
    o.mov_vol_id = Some(mov);
    o.mkheaderreg = true;
    Ok(())
}

/// `check_options()`: the target's default (the subject's `orig`), the options that exclude each
/// other.
pub fn check_options(r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    if o.targ_vol_id.is_none() {
        let _ = writeln!(
            r.out,
            "INFO: no target volume specified, assuming FreeSurfer orig volume."
        );
        o.targ_vol_id = Some("orig".to_owned());
        o.fstarg = true;
    }
    let error = if o.mov_vol_id.is_none() && !o.fstal {
        "no movable volume specified"
    } else if o.regfname.is_none() && !o.fstal {
        "no registration file specified"
    } else if o.subjectid.is_empty() && o.fstal {
        "must spec subjectid with --fstal"
    } else if o.mkheaderreg && o.fstal {
        "cannot spec both --regheader and --fstal"
    } else if o.xfmfname && o.fslregfname.is_some() {
        "cannot make reg from xfm AND fslreg "
    } else if o.mkheaderreg && o.fslregfname.is_some() {
        "cannot make reg from header and fslreg "
    } else if o.mkheaderreg && o.int_vol_id.is_some() {
        "cannot make reg from header and use an intermediate volume"
    } else {
        return Ok(());
    };
    let _ = writeln!(r.out, "ERROR: {error}");
    Err(Fatal::Exit(1))
}

/// `dump_options(stdout)`.
pub fn dump_options(r: &mut Run, o: &Options) {
    let _ = writeln!(
        r.out,
        "target  volume {}",
        or_null(o.targ_vol_id.as_deref())
    );
    let _ = writeln!(r.out, "movable volume {}", or_null(o.mov_vol_id.as_deref()));
    let _ = writeln!(r.out, "reg file       {}", or_null(o.regfname.as_deref()));
    let _ = writeln!(r.out, "LoadVol        0");
    let _ = writeln!(r.out, "ZeroCRAS       {}", i32::from(o.zero_cras));
}
