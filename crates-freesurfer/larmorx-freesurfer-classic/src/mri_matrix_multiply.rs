// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_matrix_multiply` (`mri_matrix_multiply/mri_matrix_multiply.cpp`, queue item 3.6-12): the
//! product of transforms, `-im <file>` as they are and `-iim <file>` inverted, in the order given,
//! written to each `-om <file>`. The formats by the names' last four characters: `.dat` and `.reg` a
//! tkregister registration (written: `.dat`), `.xfm` a MINC transform, with `-fsl` every file four
//! rows of four numbers; another input a MATLAB file. `-bin` rounds the rotation to -1, 0 and 1; `-s`
//! names the subject of a written `.dat`; `-v` says what is read and written.
//!
//! The status is 0 even when an output could not be written (FreeSurfer's empty branch says so on
//! purpose: kept, rule C).
//!
//! The defects (`larmorx_core::defects`; `docs/findings/freesurfer-classic-small.md`):
//! - **FS-1675** (a wrong result): a `.xfm` holds three rows; the fourth keeps the last matrix's,
//!   zeros for the first: the translation of every matrix before it is lost, and it cannot be
//!   inverted. By default the fourth row is `0 0 0 1`.
//! - **FS-1676** (memory): a matrix that cannot be inverted: the message names a file from before the
//!   arguments, and the status is 0. By default the file's name, status 1.
//! - **FS-1677** (crash): `-im`, `-iim` or `-om` given last, or more than 100 of them.
//! - **FS-1678** (a wrong result): a file without all of its matrix's numbers (an empty one, say)
//!   takes the rest from the matrix read before it. By default an error, status 1.

pub mod main {
    use std::io::Write;

    use larmorx_core::cfmt;
    use larmorx_core::defects::{FS_1675, FS_1676, FS_1677, FS_1678};
    use larmorx_freesurfer_core::cscan::Scanf;
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::log::Fatal;
    use larmorx_freesurfer_core::matrix::{
        MATRIX_REAL, Matrix, matrix_alloc, matrix_copy, matrix_multiply,
    };
    use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_inverse, matrix_print};
    use larmorx_freesurfer_core::ret::Ret;
    use larmorx_freesurfer_core::run::Settings;
    use larmorx_freesurfer_core::version::handle_version_option;
    use larmorx_freesurfer_io::cfile::CFile;
    use larmorx_freesurfer_io::matfile::matlab_read;

    use crate::small::{Run, SEGFAULT, run_main};

    /// The program's name.
    pub const NAME: &str = "mri_matrix_multiply";

    /// `IN_OUT_NAMES`, `STR_LEN`.
    const IN_OUT_NAMES: usize = 100;
    const STR_LEN: usize = 1024;

    /// `usage`'s text after its first line.
    const USAGE: &str = "options are:\n  -v verbose\n  -fsl : assume input/output are FSL-style matrix files\n  -bin : 'binarize' output matrix.\n  -s subject : use subject for subjectname in output reg.dat files\n\n'-im file' specifies input matrix files\n'-iim file' specifies input matrix files to be inverted before multiplication\n'-om file' specifies output matrix files\ninput and output files may be .dat or .xfm files\n\n mri_matrix_multiply -im M1.dat -im M2.dat -iim M3.dat -om M4.dat \n    will compute M4 = M1*M2*inv(M3)\n\n";

    /// What a registration file holds besides its matrix (`subject_name`, `ipr`, `st`,
    /// `brightness`), from the last one read.
    #[derive(Default)]
    struct Register {
        subject: Vec<u8>,
        ipr: f32,
        st: f32,
        brightness: f32,
        read: bool,
    }

    /// The options.
    #[derive(Default)]
    struct Options {
        /// The files (`None`: the option was the last argument).
        inputs: Vec<(Option<String>, bool)>,
        outputs: Vec<Option<String>>,
        subject: Option<String>,
        verbose: bool,
        fsl: bool,
        binarize: bool,
    }

    /// `mri_matrix_multiply`'s entry point.
    pub fn run(
        args: &[String],
        settings: &Settings,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> u8 {
        run_main(args, settings, out, err, main)
    }

    /// `usage(1)`.
    fn usage(r: &mut Run) -> Fatal {
        let _ = write!(r.err, "usage: {NAME} [options]\n{USAGE}");
        Fatal::Exit(1)
    }

    /// The options of the command line.
    fn options(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
        let mut o = Options::default();
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_str();
            match a {
                "-im" | "-iim" | "-om" | "-s" => {
                    i += 1;
                    let v = args.get(i).cloned();
                    match (a, v) {
                        ("-s", v) => o.subject = v,
                        ("-om", v) => o.outputs.push(v),
                        (_, v) => o.inputs.push((v, a == "-iim")),
                    }
                }
                "-v" => o.verbose = true,
                "-fsl" => o.fsl = true,
                "-bin" => o.binarize = true,
                _ => {
                    let _ = writeln!(r.err, "{NAME}: unknown option {a}");
                }
            }
            i += 1;
        }
        if o.inputs.is_empty() {
            let _ = writeln!(r.err, "{NAME}: no input files specified");
            return Err(usage(r));
        }
        if o.outputs.is_empty() {
            let _ = writeln!(r.err, "{NAME}: no output files specified");
            return Err(usage(r));
        }
        let missing = o.inputs.iter().any(|(f, _)| f.is_none()) || o.outputs.contains(&None);
        if missing {
            g.notices.add(
                &FS_1677,
                "mri_matrix_multiply: an option without its file: FreeSurfer reads past its \
                 arguments and crashes when it reaches it",
            );
            if !g.notices.reproduce() {
                let _ = writeln!(
                    r.err,
                    "{NAME}: option {} needs a file",
                    args[args.len() - 1]
                );
                return Err(Fatal::Exit(1));
            }
        }
        if o.inputs.len() > IN_OUT_NAMES || o.outputs.len() > IN_OUT_NAMES {
            g.notices.add(
                &FS_1677,
                "mri_matrix_multiply: more than 100 input or output files: FreeSurfer writes past \
                 its tables",
            );
        }
        Ok(o)
    }

    /// Whether a name's last four characters are `ext` (a shorter name has none).
    fn ends(name: &str, ext: &str) -> bool {
        name.len() >= 4 && name.ends_with(ext)
    }

    /// The input opened, or `error opening file` (`None`).
    fn open(g: &mut Globals, r: &mut Run, name: &str, mode: &str) -> Option<CFile> {
        match CFile::open(r.dir, name, mode) {
            Ok(f) => Some(f),
            Err(e) => {
                g.errno = e;
                let _ = writeln!(r.err, "{NAME}: error opening file {name}");
                None
            }
        }
    }

    /// `fscanf(fin, "%f %f %f %f", ...)` into row `row` (with `;` after them when `semi`): the
    /// numbers read replace the row's, the rest stay. Whether all four were there.
    fn row(g: &mut Globals, fp: &mut CFile, m: &mut Matrix, row: i32, semi: bool) -> bool {
        let mut sc = Scanf::new(fp);
        for c in 1..=4 {
            if let Some(x) = sc.f(&mut g.errno, true) {
                m.set_relt(row, c, x);
            }
        }
        if semi {
            sc.text(&mut g.errno, b";");
        }
        sc.finish(&mut g.errno) == 4
    }

    /// FS-1678: a file without all the numbers of its matrix: an error by default; with
    /// `reproduce` the numbers it lacks stay the last matrix's.
    fn whole(g: &mut Globals, r: &mut Run, name: &str, ok: bool) -> Option<()> {
        if ok {
            return Some(());
        }
        g.notices.add(
            &FS_1678,
            "mri_matrix_multiply: a file that does not hold a whole matrix: FreeSurfer takes the \
             numbers it lacks from the matrix read before it",
        );
        if g.notices.reproduce() {
            return Some(());
        }
        let _ = writeln!(r.err, "{NAME}: file {name} does not hold a whole matrix");
        None
    }

    /// `read_mat(argc, argv, i, in_mat)`: the file into `m`; `None` when it cannot be read (its
    /// message written).
    fn read_mat(
        g: &mut Globals,
        r: &mut Run,
        o: &Options,
        reg: &mut Register,
        name: &str,
        m: &mut Matrix,
    ) -> Result<Option<()>, Fatal> {
        if (ends(name, ".dat") || ends(name, ".reg")) && !o.fsl {
            let Some(mut fp) = open(g, r, name, "r") else {
                return Ok(None);
            };
            if o.verbose {
                let _ = writeln!(r.out, "reading transform from .dat file {name}");
            }
            let mut sc = Scanf::new(&mut fp);
            if let Some(s) = sc.s(&mut g.errno, usize::MAX, true) {
                reg.subject = s;
            }
            sc.finish(&mut g.errno);
            for v in [&mut reg.ipr, &mut reg.st, &mut reg.brightness] {
                let mut sc = Scanf::new(&mut fp);
                if let Some(x) = sc.f(&mut g.errno, true) {
                    *v = x;
                }
                sc.finish(&mut g.errno);
            }
            let mut ok = true;
            for i in 1..=4 {
                ok &= row(g, &mut fp, m, i, false);
            }
            let _ = fp.close();
            reg.read = true;
            return Ok(whole(g, r, name, ok));
        } else if ends(name, ".xfm") && !o.fsl {
            let Some(mut fp) = open(g, r, name, "r") else {
                return Ok(None);
            };
            if o.verbose {
                let _ = writeln!(r.out, "reading transform from .xfm file {name}");
            }
            loop {
                match fp.fgets(STR_LEN) {
                    Some(l) if l.starts_with(b"Linear_Transform") => break,
                    Some(_) => {}
                    None => {
                        let _ = fp.close();
                        let _ = writeln!(r.err, "{NAME}: premature EOF in file {name}");
                        return Ok(None);
                    }
                }
            }
            let mut ok = true;
            for i in 1..=3 {
                ok &= row(g, &mut fp, m, i, i == 3);
            }
            let _ = fp.close();
            if whole(g, r, name, ok).is_none() {
                return Ok(None);
            }
            let last: [f32; 4] = std::array::from_fn(|j| m.relt(4, j as i32 + 1));
            if last != [0.0, 0.0, 0.0, 1.0] {
                g.notices.add(
                    &FS_1675,
                    "mri_matrix_multiply: a .xfm file without a last row: FreeSurfer keeps the last \
                     matrix's (zeros for the first), so translations are lost",
                );
                if !g.notices.reproduce() {
                    for (j, x) in [0.0, 0.0, 0.0, 1.0].into_iter().enumerate() {
                        m.set_relt(4, j as i32 + 1, x);
                    }
                }
            }
        } else if o.fsl {
            let Some(mut fp) = open(g, r, name, "r") else {
                return Ok(None);
            };
            if o.verbose {
                let _ = writeln!(r.out, "reading matrix from fsl file {name}");
            }
            let mut ok = true;
            for i in 1..=4 {
                ok &= row(g, &mut fp, m, i, i == 3);
            }
            let _ = fp.close();
            return Ok(whole(g, r, name, ok));
        } else {
            let Some(t) = matlab_read(g, r.out, r.err, r.dir, name)? else {
                let _ = writeln!(
                    r.out,
                    "{NAME}: unknown input matrix file type for file {name}"
                );
                return Ok(None);
            };
            if o.verbose {
                let _ = writeln!(r.out, "---------- {name} ------------");
                let mut buf = Vec::new();
                matrix_print(g, Some(&mut buf), r.out, r.err, Some(&t), 5);
                r.out.extend_from_slice(&buf);
            }
            matrix_copy(g, r.out, r.err, Some(&t), Some(m))?;
        }
        Ok(Some(()))
    }

    /// `write_mat(argc, argv, i, out_mat)`: the product written to `name` (messages when it cannot
    /// be).
    fn write_mat(
        g: &mut Globals,
        r: &mut Run,
        o: &Options,
        reg: &Register,
        name: &str,
        m: &Matrix,
    ) {
        let rows = |n: i32, f: &dyn Fn(f64) -> String, lead: &str, last: &str| -> String {
            (1..=n)
                .map(|i| {
                    let v: Vec<String> = (1..=4).map(|j| f(f64::from(m.relt(i, j)))).collect();
                    let end = if i == n { last } else { "" };
                    format!("{lead}{}{end}\n", v.join(" "))
                })
                .collect()
        };
        let six = |x: f64| cfmt::f(x, 6);
        let mut text: Vec<u8> = Vec::new();
        if ends(name, ".dat") && !o.fsl {
            if o.verbose {
                let _ = writeln!(r.out, "writing transform to .dat file {name}");
            }
            let Some(fp) = open(g, r, name, "w") else {
                return;
            };
            if !reg.read {
                let _ = writeln!(
                    r.err,
                    "{NAME}: extra parameters for .dat file {name} undefined\n{NAME}: (not writing this file)"
                );
                let _ = fp.close();
                return;
            }
            match &o.subject {
                Some(s) => text.extend_from_slice(s.as_bytes()),
                None => text.extend_from_slice(&reg.subject),
            }
            text.push(b'\n');
            for v in [reg.ipr, reg.st, reg.brightness] {
                let _ = writeln!(text, "{}", six(f64::from(v)));
            }
            text.extend_from_slice(rows(4, &six, "", "").as_bytes());
            text.extend_from_slice(b"round\n");
            put(fp, &text);
        } else if ends(name, ".xfm") && !o.fsl {
            let Some(fp) = open(g, r, name, "w") else {
                return;
            };
            if o.verbose {
                let _ = writeln!(r.out, "writing transform to .xfm file {name}");
            }
            let _ = write!(
                text,
                "MNI Transform File\n% Generated by {NAME}\n\nTransform_Type = Linear;\nLinear_Transform =\n"
            );
            text.extend_from_slice(rows(3, &|x| cfmt::e(x, 6), "   ", ";").as_bytes());
            put(fp, &text);
        } else if o.fsl {
            let Some(fp) = open(g, r, name, "w") else {
                return;
            };
            if o.verbose {
                let _ = writeln!(r.out, "writing transform to fsl file {name}");
            }
            put(fp, rows(4, &six, "", "").as_bytes());
        } else {
            let _ = writeln!(
                r.err,
                "{NAME}: unknown output matrix file type for file {name}"
            );
        }
    }

    /// The text written and the file closed.
    fn put(mut fp: CFile, text: &[u8]) {
        let _ = fp.write_all(text);
        let _ = fp.close();
    }

    /// `main(argc, argv)`.
    fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<u8, Fatal> {
        let mut argv = vec![NAME.to_owned()];
        argv.extend(args.iter().cloned());
        let (nargs, argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
        if nargs != 0 && argv.len() == 1 {
            return Err(Fatal::Exit(0));
        }
        if argv.len() == 1 {
            return Err(usage(r));
        }
        let o = options(g, r, &argv[1..])?;
        let mut m = matrix_alloc(g, r.out, r.err, 4, 4, MATRIX_REAL)?.expect("a small matrix");
        let mut result = matrix_identity(g, r.out, r.err, 4, None)?
            .into_new()
            .expect("a small matrix");
        let mut reg = Register::default();
        for (name, invert) in &o.inputs {
            let Some(name) = name else {
                return Err(Fatal::Exit(SEGFAULT));
            };
            if read_mat(g, r, &o, &mut reg, name, &mut m)?.is_none() {
                let _ = writeln!(r.err, "{NAME}: exiting...");
                return Err(Fatal::Exit(1));
            }
            if *invert {
                if o.verbose {
                    let _ = writeln!(r.out, "inverting matrix");
                }
                let from = m.clone();
                if let Ret::Null = matrix_inverse(g, r.out, r.err, Some(&from), Some(&mut m))? {
                    return Err(singular(g, r, name));
                }
            }
            let from = result.clone();
            matrix_multiply(g, r.out, r.err, Some(&from), Some(&m), Some(&mut result))?;
        }
        if o.binarize {
            for i in 1..4 {
                for j in 1..4 {
                    let v = f64::from(result.relt(i, j));
                    let b = if v > 0.5 {
                        1.0
                    } else if v < -0.5 {
                        -1.0
                    } else {
                        0.0
                    };
                    result.set_relt(i, j, b);
                }
            }
        }
        for name in &o.outputs {
            let Some(name) = name else {
                return Err(Fatal::Exit(SEGFAULT));
            };
            write_mat(g, r, &o, &reg, name, &result);
        }
        Ok(0)
    }

    /// A matrix that cannot be inverted (FS-1676). What FreeSurfer reads before its arguments is an
    /// empty text or no text at all (a crash), by the option's place: the empty text here.
    fn singular(g: &mut Globals, r: &mut Run, name: &str) -> Fatal {
        g.notices.add(
            &FS_1676,
            "mri_matrix_multiply: a matrix that cannot be inverted: FreeSurfer names a file from \
             before its arguments and ends with status 0",
        );
        if g.notices.reproduce() {
            let _ = writeln!(r.err, "{NAME}: couldn't invert matrix from file ");
            return Fatal::Exit(0);
        }
        let _ = writeln!(r.err, "{NAME}: couldn't invert matrix from file {name}");
        Fatal::Exit(1)
    }
}
